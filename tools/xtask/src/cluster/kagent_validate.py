# Run by `cargo xtask cluster kagent-check` as `python3 -I -c <this file> CRDS MANIFESTS API_GROUP_PREFIX`:
# every kagent resource of MANIFESTS is valid against the schema of its CRD in CRDS (a render of the CRDs chart).
# The CRDs' CEL rules are not checked, only their schemas. Exit status 1 when a resource is not valid.
import sys
import yaml
import jsonschema

crds = {}
for doc in yaml.safe_load_all(open(sys.argv[1])):
    if doc and doc.get("kind") == "CustomResourceDefinition":
        crds[doc["spec"]["names"]["kind"]] = doc
bad = 0
for doc in yaml.safe_load_all(open(sys.argv[2])):
    if not doc or not doc["apiVersion"].startswith(sys.argv[3]):
        continue
    version = doc["apiVersion"].split("/")[1]
    served = [v for v in crds[doc["kind"]]["spec"]["versions"] if v["name"] == version]
    if not served:
        print(f"FAIL {doc['kind']} {doc['metadata']['name']}: the CRD has no version {version}")
        bad = 1
        continue
    # The CRDs write regular expressions with POSIX classes, which Python's `re` reads as something else: those messages are not ours.
    errors = [e for e in jsonschema.Draft7Validator(served[0]["schema"]["openAPIV3Schema"]).iter_errors(doc)
              if "[:" not in str(e.schema.get("pattern", ""))]
    if errors:
        print(f"FAIL {doc['kind']} {doc['metadata']['name']}: " + "; ".join(e.message[:160] for e in errors))
        bad = 1
    else:
        print(f"ok   {doc['kind']} {doc['metadata']['name']} is valid against the CRD")
sys.exit(bad)
