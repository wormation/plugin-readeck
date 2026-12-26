"""Extract only operation keys and input constraints from the local Readeck spec."""
import json
from pathlib import Path


def project(source):
    schemas = source["components"]["schemas"]

    def fields(schema):
        if "$ref" in schema:
            return fields(schemas[schema["$ref"].split("/")[-1]])
        result = {}
        for parent in schema.get("allOf", []):
            result.update(fields(parent))
        for name, spec in schema.get("properties", {}).items():
            result[name] = constraint(spec, name in schema.get("required", []))
        return result

    def constraint(spec, required):
        result = {k: spec[k] for k in ("minimum", "maximum", "maxLength", "enum", "format")
                  if k in spec}
        result["type"] = "array" if "items" in spec else spec.get("type", "string")
        if "enum" in spec.get("items", {}):
            result["enum"] = spec["items"]["enum"]
        if required:
            result["required"] = True
        return result

    api = {}
    for path, methods in source["paths"].items():
        for method, operation in methods.items():
            if method == "parameters":
                continue
            params = {p["name"]: constraint(p["schema"], p.get("required"))
                      for p in operation.get("parameters", []) if p["in"] == "query"}
            content = operation.get("requestBody", {}).get("content", {})
            if content:
                params.update(fields(next(iter(content.values()))["schema"]))
            api[f"{method.upper()} {path}"] = params
    return api


def snapshot():
    return project(json.loads(Path("openapi-spec.json").read_text()))


if __name__ == "__main__":
    Path("api.json").write_text(json.dumps(snapshot(), indent=2) + "\n")
