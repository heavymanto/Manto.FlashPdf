# Security Policy

## Supported versions

The project is young: the `main` branch is the supported one.

| Version | Supported |
| ------- | --------- |
| `main`  | ✅ |
| `v0.1.0` | ✅ (early access) |

## What counts as a security issue here

MantoConvertPdf opens documents it does not control. Reports that matter
most:

- a crash, hang or out-of-bounds read triggered by a crafted DOCX
  (a malformed zip, a truncated part, adversarial XML);
- unbounded memory use that depends on the content of the document —
  decompression is supposed to be bounded on both the entry reader and
  the streaming reader, and the document structure is validated before
  use;
- any case where the program **writes something other than what the user
  asked** (an output path that was not requested, a file overwritten
  without the overwrite flag);
- non-deterministic output that could hide tampering.

The converter is designed to fail with typed errors (`EngineError`,
`PkgError`, …), never to panic or hang on untrusted input. If you can make
it panic, that is a report.

## Reporting a vulnerability

Use GitHub's **private vulnerability reporting**: the *Report a
vulnerability* button on the Security tab reaches the maintainer without
public exposure. Please do not open a public issue for security matters.
