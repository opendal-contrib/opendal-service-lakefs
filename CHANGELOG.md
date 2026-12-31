# Changelog

## Unreleased

### Fixed

- Recognize slash-terminated lakeFS objects as directories in listings, fixing directory markers and recursive listing under configured subroots.
- Preserve trailing slashes when deleting object keys, so deleting a directory prefix or subroot marker leaves coexisting files and adjacent prefixes intact.
