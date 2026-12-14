# tf development

Rules for working on this repository (the cli, the skills, the installer). They are not shipped:
`skill/AGENTS.md` is the one installed for users.

## before 1.0.0

Versions before 1.0.0 (the first stable version) carry no backward-compatible code and no cleanup
code: no shims, no migrations, no removal of files of earlier versions, no support for old formats.
Exception: the task explicitly requires it. A one-time cleanup or migration is done manually, or by
an agent once, and is not written into the cli, the installer or the skills.
