# Server and listserver reference materials

Seihai is a client. Anyone expanding it into the gserver or listserver space (or writing a companion server) will find outside notes useful.

Earlier analysis material is not in this repository. Public notes live in [`squirelworks/Graal_analysis`](https://github.com/squirelworks/Graal_analysis) (see `server-notes/` and related docs there).

## Protocol surface that is stable

The packing (`gchar` / `gshort` / `gint*`), the two-byte big-endian frame, the login type-shift that selects the encryption generation, the `servers.txt` multi-world layout, and the GRACC001 / GLEVNW01 on-disk formats are the load-bearing contracts. Everything else (specific baddy modes, horses, weapon bytecode, the exact listserver discovery mechanism) can be modernized.
