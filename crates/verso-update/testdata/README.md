# Test fixtures

`latest.json` and the two archives are a small release made by `verso-release pack`. The signatures
over it were made with three throwaway test keys whose secret halves were
deleted; `test.pub`, `other.pub` and `catalog.pub` are never trusted by a build.

| File | Signed with | Trusted comment |
|---|---|---|
| `latest.json.minisig` | test | `verso 0.3.0` |
| `latest.json.other.minisig` | other | `verso 0.3.0` |
| `latest.json.comment.minisig` | test | `verso 0.2.0` (wrong version) |
| `latest.json.legacy.minisig` | test, legacy format (`-l`) | `verso 0.3.0` |
| `latest.json.catalog.minisig` | catalog | `verso 0.3.0` |
| `catalog.json.minisig` | catalog | `verso-dictionaries 2026-12-01` |
| `catalog.json.release.minisig` | test | `verso-dictionaries 2026-12-01` |

`catalog.json` is a dictionary catalog made by `verso-release catalog` from
three built packs; `catalog.pub` plays the catalog key.

Tests that need other releases sign them with a per-run Ed25519 key through the `minisign` dev-dependency (its default algorithm, SLH-DSA, can't be read by `minisign-verify`).

To change `latest.json` or `catalog.json`, make new keys and signatures:

```sh
minisign -G -W -f -p test.pub -s test.key
minisign -G -W -f -p other.pub -s other.key
minisign -G -W -f -p catalog.pub -s catalog.key
minisign -S -s test.key -m latest.json -t "verso 0.3.0" -x latest.json.minisig
minisign -S -s other.key -m latest.json -t "verso 0.3.0" -x latest.json.other.minisig
minisign -S -s test.key -m latest.json -t "verso 0.2.0" -x latest.json.comment.minisig
minisign -S -l -s test.key -m latest.json -t "verso 0.3.0" -x latest.json.legacy.minisig
minisign -S -s catalog.key -m latest.json -t "verso 0.3.0" -x latest.json.catalog.minisig
minisign -S -s catalog.key -m catalog.json -t "verso-dictionaries 2026-12-01" -x catalog.json.minisig
minisign -S -s test.key -m catalog.json -t "verso-dictionaries 2026-12-01" -x catalog.json.release.minisig
rm test.key other.key catalog.key
```
