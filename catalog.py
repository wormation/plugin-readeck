"""Compile editor controls and guest request rules from the same route table."""
import json
import sys
from pathlib import Path

API = json.loads(Path("api.json").read_text())
PROTECTED = {
    "POST /oauth/device", "POST /oauth/token", "POST /oauth/revoke",
    "POST /bookmarks/import/wallabag",
}

# Stable operation key, user-facing action, exact OpenAPI operation.
GROUPS = {
    "bookmark": [
        ("list", "List or search bookmarks", "GET /bookmarks"),
        ("save", "Save bookmark", "POST /bookmarks"),
        ("get", "Get bookmark", "GET /bookmarks/{id}"),
        ("update", "Update bookmark", "PATCH /bookmarks/{id}"),
        ("delete", "Delete bookmark", "DELETE /bookmarks/{id}"),
    ],
    "article": [
        ("article", "Read as HTML", "GET /bookmarks/{id}/article"),
        ("markdown", "Read as Markdown", "GET /bookmarks/{id}/article.{format}"),
    ],
    "sharing": [
        ("link", "Create public link", "GET /bookmarks/{id}/share/link"),
        ("email", "Send by email", "POST /bookmarks/{id}/share/email"),
    ],
    "label": [
        ("labels", "List labels", "GET /bookmarks/labels"),
        ("label", "Get label", "GET /bookmarks/labels?name={name}"),
        ("rename", "Rename label", "PATCH /bookmarks/labels?name={name}"),
        ("remove", "Remove label from all bookmarks", "DELETE /bookmarks/labels?name={name}"),
    ],
    "highlight": [
        ("highlights", "List all highlights", "GET /bookmarks/annotations"),
        ("byBookmark", "List highlights on a bookmark", "GET /bookmarks/{id}/annotations"),
        ("highlight", "Create highlight", "POST /bookmarks/{id}/annotations"),
        ("recolor", "Change highlight color", "PATCH /bookmarks/{id}/annotations/{annotation_id}"),
        ("erase", "Delete highlight", "DELETE /bookmarks/{id}/annotations/{annotation_id}"),
    ],
    "collection": [
        ("collections", "List collections", "GET /bookmarks/collections"),
        ("createCollection", "Create collection", "POST /bookmarks/collections"),
        ("collection", "Get collection", "GET /bookmarks/collections/{id}"),
        ("updateCollection", "Update collection", "PATCH /bookmarks/collections/{id}"),
        ("deleteCollection", "Delete collection", "DELETE /bookmarks/collections/{id}"),
    ],
    "sync": [
        ("changes", "List changed bookmarks", "GET /bookmarks/sync"),
        ("sync", "Fetch bookmark content", "POST /bookmarks/sync"),
    ],
    "cookbook": [
        ("extract", "Extract from URL", "GET /cookbook/extract"),
        ("extractHtml", "Extract from supplied HTML", "POST /cookbook/extract"),
        ("testUrls", "List test URLs", "GET /cookbook/urls"),
    ],
    "instance": [
        ("info", "Get server information", "GET /info"),
        ("profile", "Get my profile and permissions", "GET /profile"),
    ],
    "oauth": [("register", "Register public OAuth client", "POST /oauth/client")],
}
IMPORTS = {
    "browser": ("Browser bookmarks", "html", "text/html"),
    "csv": ("CSV / Instapaper", "csv", "text/csv"),
    "goodlinks": ("GoodLinks", "json", "application/json"),
    "pinboard": ("Pinboard", "json", "application/json"),
    "linkwarden": ("Linkwarden", "json", "application/json"),
    "pocket-file": ("Pocket Saves", "html", "text/html"),
    "readwise": ("Readwise", "csv", "text/csv"),
    "text": ("Text file · one URL per line", "txt", "text/plain"),
}
FILES = {
    "export": [(fmt, f"Download {name}", "GET /bookmarks/{id}/article.{format}")
               for fmt, name in [("epub", "EPUB"), ("md", "Markdown")]],
    "import": [(key, name, f"POST /bookmarks/import/{key}")
               for key, (name, _, _) in IMPORTS.items()],
}

BOOKMARK = dict(path="/bookmarks", items="", search="search", query={"limit": {"value": "100"}},
                label=["/title", "/url"], detail="/site_name", value="/id")
COLLECTION = dict(path="/bookmarks/collections", items="", query={"limit": {"value": "100"}},
                  label=["/name"], value="/id")
LABEL = dict(path="/bookmarks/labels", items="", label=["/name"], value="/name")
LOOKUPS = {
    "bookmarkId": BOOKMARK, "bookmarkFilter": BOOKMARK, "syncIds": BOOKMARK,
    "collectionId": COLLECTION, "collection": COLLECTION,
    "annotationId": dict(path="/bookmarks/{bookmarkId}/annotations", items="",
                         label=["/text", "/id"], value="/id"),
    "labelName": LABEL, "labelFilter": LABEL, "labels": LABEL, "collection_labels": LABEL,
    "add_labels": LABEL, "remove_labels": LABEL,
}
LABELS = {
    "bookmarkId": "Bookmark", "annotationId": "Highlight", "collectionId": "Collection",
    "labelName": "Current label", "newName": "New label", "collectionName": "Collection name",
    "url": "Page URL", "html": "Page HTML", "sourceHtml": "Page HTML",
    "email": "Recipient email", "format": "Email format",
    "with_notes": "Include notes and highlights", "lang": "Language code", "is_marked": "Favorite",
    "is_archived": "Archived", "is_pinned": "Pinned", "is_deleted": "Schedule deletion",
    "bookmarkFilter": "Bookmark ID filter", "collection": "In collection", "labelFilter": "Label filter",
    "syncIds": "Bookmarks to fetch", "syncSort": "Sync order", "with_json": "Include JSON",
    "with_html": "Include HTML", "with_markdown": "Include Markdown", "since": "Changed since",
    "type": "Bookmark types", "read_status": "Reading status", "read_progress": "Read progress (%)",
    "start_selector": "Start XPath", "end_selector": "End XPath", "offset": "Skip first",
    "limit": "Page size", "pages": "Maximum pages", "seed": "Random seed",
    "client_uri": "Client website (HTTPS)", "logo_uri": "Logo (PNG data URI)",
    "redirect_uris": "Redirect URIs", "software_id": "Software ID",
    "accept": "Return as", "resource_prefix": "Resource URL prefix",
    "filter_is_marked": "Favorites", "filter_is_archived": "Archived",
    "filter_lang": "Language code", "collection_labels": "Label filter",
    "collection_title": "Title filter", "collection_is_marked": "Favorites",
    "collection_is_archived": "Archived", "collection_is_deleted": "Schedule deletion",
}
ADVANCED_FILTERS = {"seed", "filter_title", "author", "site", "filter_lang", "type",
                    "is_loaded", "has_errors", "has_labels", "has_notes", "range_start",
                    "range_end", "bookmarkFilter"}
HELP = {
    "labels": "Sets the full label list. To remove all labels, enter [].",
    "syncIds": "Choose a bookmark or supply several IDs. Keep batches small for article content.",
    "labelFilter": "Choose a label or enter a Readeck label filter.",
    "bookmarkId": "Choose by title or enter an ID.",
    "published": "Use a timestamp or type null to clear the publication date.",
    "pages": "Stop on a short page. Choose 1–10 pages per input.",
    "seed": "Use with random sort for repeatable results (0–999999).",
    "sort": "Prefix a field with - for descending order.",
    "html": "Readeck uses this source instead of fetching the page.",
    "since": "Include deletions since this timestamp. Leave blank for current bookmarks.",
    "range_start": "Start of the date range.", "range_end": "End of the date range.",
    "is_deleted": "Yes schedules deletion. No cancels a scheduled deletion.",
    "grant_types": "Authorization code requires at least one redirect URI.",
    "resource_prefix": "Use % to insert the bookmark ID into article resource links.",
}
PLACEHOLDER = {
    "url": "https://example.org/article", "email": "reader@example.org",
    "start_selector": "/p[1]", "end_selector": "/p[1]", "color": "yellow",
    "bookmarkId": "{{ $json.id }}", "annotationId": "{{ $json.id }}",
    "collectionId": "{{ $json.id }}", "labelName": "{{ $json.name }}",
    "lang": "en", "read_anchor": "article p:nth-child(2)",
}


def select(name, label, pairs, **extra):
    return dict(name=name, label=label, type="select", runtimeExpression=False,
                options=[dict(value=k, label=v) for k, v in pairs], **extra)


def control(name, rule):
    base = name.removeprefix("collection_")
    label = LABELS.get(name, LABELS.get(base, base.replace("_", " ").capitalize()))
    kind = rule["type"]
    options = rule.get("enum", [])
    help_text = HELP.get("labelFilter" if name == "collection_labels" else base, "")
    if kind == "boolean":
        choices = [("omit", "Leave unset"), ("true", "Yes"), ("false", "No")]
        field = select(name, label, choices, default="omit")
    elif kind == "string" and options:
        pairs = [(v, v.upper() if v in ("html", "epub", "json") else v) for v in options]
        if not rule.get("required"):
            pairs.insert(0, ("omit", "Leave unset"))
        field = select(name, label, pairs, default=rule.get("default", pairs[0][0]))
    else:
        widget = "text" if name in ("html", "sourceHtml", "note", "description", "logo_uri") else "string"
        field = dict(name=name, label=label, type=widget, expression=True)
        if kind == "integer":
            field["type"] = "number"
        if kind == "array":
            help_text += " Comma-separated or JSON array."
            if options:
                help_text += " Values: " + ", ".join(options) + "."
        if rule.get("format") == "date-time":
            field["placeholder"] = "2026-01-01T00:00:00Z"
        if name in PLACEHOLDER:
            field["placeholder"] = PLACEHOLDER[name]
    if help_text:
        field["description"] = help_text.strip()
    if rule.get("required"):
        field["required"] = True
    if "default" in rule:
        field["default"] = rule["default"]
    return field


def parameters(resource, op, key):
    """Keep path IDs separate from list filters and similarly named body values."""
    params = {}
    for token, name in [("{id}", "collectionId" if resource == "collection" else "bookmarkId"),
                        ("{annotation_id}", "annotationId"), ("{name}", "labelName")]:
        if token in key:
            params[name] = dict(type="string", required=True, token=token)
    if resource == "import":
        return params
    for wire, spec in API[key].items():
        if wire == "with_resources":
            continue
        name = wire
        if wire == "name":
            name = "newName" if op == "rename" else "collectionName"
        if wire == "id":
            name = "syncIds" if op == "sync" else "bookmarkFilter"
        if wire == "sort" and op == "sync":
            name = "syncSort"
        if wire == "labels" and spec["type"] == "string":
            name = "labelFilter"
        if op == "extractHtml" and wire == "html":
            name = "sourceHtml"
        if op == "list" and wire in ("is_archived", "is_marked", "title", "lang"):
            name = "filter_" + wire
        if resource == "collection" and wire not in ("name", "limit", "offset", "is_pinned"):
            name = "collection_" + wire
        rule = dict(spec, wire=wire)
        if op == "list" and name in ADVANCED_FILTERS:
            rule["advanced"] = True
        if name in ("email", "newName", "url", "syncIds", "sourceHtml"):
            rule["required"] = True
        if name == "published":
            rule.update(type="string", nullable=True)
        if name in ("limit", "offset"):
            rule.update(default=25 if name == "limit" else 0, minimum=1 if name == "limit" else 0, required=True)
        if name == "with_json":
            rule["default"] = "true"
        if name == "format":
            rule.update(default="html", required=True)
        params[name] = rule
    if resource == "cookbook" and op != "testUrls":
        params["accept"] = dict(type="string", enum=["json", "html"], required=True, default="json")
    return params


def compile_form(groups, kind):
    resources = select("resource", "Resource", [(r, "OAuth client" if r == "oauth" else r.title())
                       for r in groups], required=True, searchable=True, default=next(iter(groups)))
    operations = select("operation", "Operation", [], required=True, searchable=True, dependsOn="resource")
    routes, fields, confirmations = {}, {}, []
    for resource, entries in groups.items():
        for op, label, key in entries:
            method, path = key.split()
            operations["options"].append(dict(value=op, label=label, parents=[resource]))
            params = parameters(resource, op, key)
            route = dict(kind=kind, resource=resource, method=method, path=path, params=params)
            routes[op] = route
            if resource == "import":
                _, ext, mime = IMPORTS[op]
                route["upload"] = dict(format="form-data", field="data", filename="bookmarks."+ext,
                                       mediaType=mime)
            for name, rule in params.items():
                field = control(name, rule)
                if name not in fields:
                    fields[name] = dict(field, showIf={"operation": []})
                current = fields[name]
                if field["type"] != current["type"] or field.get("options") != current.get("options"):
                    raise ValueError(f"{op}: incompatible control {name}")
                if not field.get("required"):
                    current.pop("required", None)
                current["showIf"]["operation"].append(op)
                if rule.get("advanced"):
                    current["showIf"]["filters"] = ["all"]
                if rule.get("wire") == "is_deleted":
                    route["deletion"] = name
                    confirmations.append(select("schedule_" + op, "Confirm scheduled deletion",
                        [(op, "Schedule this " + resource + " for deletion")], required=True,
                        confirmationFor="operation", showIf={"operation": [op], name: ["true"]}))
            if method == "DELETE" or op in ("link", "email", "register") or resource == "import":
                route["confirm"] = "confirm_" + op
                message = ("Import the incoming binary file with Readeck defaults. One import per input."
                           if resource == "import" else "Check the selected account and target before running.")
                confirmations.append(select(route["confirm"], "Confirm action", [(op, label)],
                                            required=True, confirmationFor="operation",
                                            showIf={"operation": [op]}, description=message))
    # Keep uncommon filters out of the initial bookmark search.
    if kind == "readeck.api":
        fields["filters"] = select("filters", "Search filters", [("common", "Common"), ("all", "All filters")],
                                   default="common", showIf={"operation": ["list"]})
    # Put IDs and mandatory inputs before optional filters, pagination and output.
    def rank(f):
        name = f["name"]
        if name in ("bookmarkId", "collectionId", "annotationId", "labelName"):
            return 0
        if name in ("limit", "offset"):
            return 6
        if f.get("required"):
            return 1
        if name == "filters":
            return 3
        if name in ADVANCED_FILTERS:
            return 4
        return 5 if name == "sort" else 2
    form = dict(fields=[resources, operations, *sorted(fields.values(), key=rank)],
                lookups={k: v for k, v in LOOKUPS.items() if k in fields})
    if kind == "readeck.api":
        form.update(pagedReads=True)
        form["fields"].append(dict(name="pages", type="number", label=LABELS["pages"], default=1,
                                   description=HELP["pages"], runtimeExpression=False,
                                   showIf={"operation": ["list", "collections", "highlights"]}))
    else:
        form.update(uploadFormats=["form-data"])
    form["fields"].extend(confirmations)
    raw = dict(name="useRawData", type="boolean", widget="checkbox", label="Raw data (full response)",
               default=False, runtimeExpression=False, description="Keep status, headers and body in one item.")
    if kind == "readeck.files":
        raw["showIf"] = {"resource": ["import"]}
    form["fields"].append(raw)
    return form, routes


def compile_all():
    forms, routes = {}, {}
    for name, groups in [("api", GROUPS), ("files", FILES)]:
        form, table = compile_form(groups, "readeck." + name)
        forms[name] = form
        assert not routes.keys() & table.keys()
        routes.update(table)
    covered = {r["method"] + " " + r["path"] for r in routes.values()}
    assert not covered & PROTECTED
    assert covered | PROTECTED == API.keys(), (covered | PROTECTED) ^ API.keys()
    return {**forms, "routes": routes}


if __name__ == "__main__":
    for filename, data in compile_all().items():
        Path(sys.argv[1], filename + ".json").write_text(json.dumps(data, separators=(",", ":")))
